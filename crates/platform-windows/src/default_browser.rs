//! Registering Sid as a browser Windows can offer in Settings > Default apps, and finding out
//! whether the person has chosen it.
//!
//! Windows does not let a program choose the default for its user, so [`register`] only makes Sid
//! appear in the list (under `HKEY_CURRENT_USER`, so it needs no administrator), and
//! [`open_default_apps_settings`] takes the person to the page where they choose. The MSI in
//! `packaging/windows/Sid.wxs` writes the same values; the two are checked against each other.

use std::path::Path;

use crate::{Error, Result};

/// The class of Sid's web documents and links.
pub const PROG_ID: &str = "SidHTML";
/// The name Sid is registered under in `RegisteredApplications` and the default-apps page.
pub const REGISTERED_NAME: &str = "Sid";
/// Where the browser's description starts, below `HKEY_CURRENT_USER`.
pub const CLIENT_KEY: &str = r"Software\Clients\StartMenuInternet\Sid";
/// The file types Sid offers to open.
pub const HTML_EXTENSIONS: [&str; 5] = [".htm", ".html", ".shtml", ".xht", ".xhtml"];

const CLASS_KEY: &str = r"Software\Classes\SidHTML";
const CAPABILITIES_KEY: &str = r"Software\Clients\StartMenuInternet\Sid\Capabilities";
const SETTINGS_ADDRESS: &str = "ms-settings:defaultapps?registeredAppUser=Sid";

/// One registry value to write below `HKEY_CURRENT_USER`, as a `REG_SZ` string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryValue {
    /// The key, without the root.
    pub key: String,
    /// The value's name; `None` is the key's (Default) value.
    pub name: Option<String>,
    pub value: String,
}

impl RegistryValue {
    fn new(key: impl Into<String>, name: Option<&str>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            name: name.map(str::to_owned),
            value: value.into(),
        }
    }
}

/// Everything [`register`] writes for a Sid installed at `exe`, in the order it is written.
/// `exe` is the full path of `SID.exe`, without quotes.
pub fn registry_values(exe: &str) -> Vec<RegistryValue> {
    let icon = format!("\"{exe}\",0");
    let mut values = vec![
        RegistryValue::new(CLASS_KEY, None, "Sid HTML Document"),
        RegistryValue::new(CLASS_KEY, Some("FriendlyTypeName"), "Sid HTML Document"),
        RegistryValue::new(CLASS_KEY, Some("AppUserModelId"), crate::APP_USER_MODEL_ID),
        RegistryValue::new(format!(r"{CLASS_KEY}\DefaultIcon"), None, icon.clone()),
        RegistryValue::new(
            format!(r"{CLASS_KEY}\shell\open\command"),
            None,
            format!("\"{exe}\" \"%1\""),
        ),
        RegistryValue::new(CLIENT_KEY, None, REGISTERED_NAME),
        RegistryValue::new(format!(r"{CLIENT_KEY}\DefaultIcon"), None, icon),
        RegistryValue::new(
            format!(r"{CLIENT_KEY}\shell\open\command"),
            None,
            format!("\"{exe}\""),
        ),
        RegistryValue::new(CAPABILITIES_KEY, Some("ApplicationName"), REGISTERED_NAME),
        RegistryValue::new(
            CAPABILITIES_KEY,
            Some("ApplicationDescription"),
            "Sid browser",
        ),
        RegistryValue::new(
            CAPABILITIES_KEY,
            Some("ApplicationIcon"),
            format!("{exe},0"),
        ),
    ];
    let urls = format!(r"{CAPABILITIES_KEY}\URLAssociations");
    for scheme in ["http", "https"] {
        values.push(RegistryValue::new(urls.clone(), Some(scheme), PROG_ID));
    }
    let files = format!(r"{CAPABILITIES_KEY}\FileAssociations");
    for extension in HTML_EXTENSIONS {
        values.push(RegistryValue::new(files.clone(), Some(extension), PROG_ID));
    }
    values.push(RegistryValue::new(
        format!(r"{CAPABILITIES_KEY}\StartMenu"),
        Some("StartMenuInternet"),
        REGISTERED_NAME,
    ));
    values.push(RegistryValue::new(
        r"Software\RegisteredApplications",
        Some(REGISTERED_NAME),
        CAPABILITIES_KEY,
    ));
    // So that Sid is listed under "Open with" for these files.
    for extension in HTML_EXTENSIONS {
        values.push(RegistryValue::new(
            format!(r"Software\Classes\{extension}\OpenWithProgids"),
            Some(PROG_ID),
            "",
        ));
    }
    values
}

/// The path of the executable as it is written into command lines: no verbatim prefix. `None`
/// when it cannot be registered: not an absolute Windows path, or a character that would end the
/// quotes of a command line or be taken for one of the shell's `%` placeholders.
pub fn registrable_path(path: &str) -> Option<String> {
    let path = path
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{rest}"))
        .or_else(|| path.strip_prefix(r"\\?\").map(str::to_owned))
        .unwrap_or_else(|| path.to_owned());
    let bytes = path.as_bytes();
    let drive = bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let share = path.starts_with(r"\\") && path.len() > 2;
    let clean = !path.chars().any(|c| c.is_control() || c == '"' || c == '%');
    (clean && (drive || share)).then_some(path)
}

/// Makes Sid appear among the browsers Windows offers, for the signed-in user. `exe` is the path
/// of `SID.exe`.
pub fn register(exe: &Path) -> Result<()> {
    let exe = exe
        .to_str()
        .and_then(registrable_path)
        .ok_or_else(|| Error::invalid("Sid\u{2019}s installation path cannot be registered."))?;
    imp::write(&registry_values(&exe))
}

/// Whether the person has chosen Sid for both `http` and `https`.
pub fn is_default() -> Result<bool> {
    imp::is_default()
}

/// Opens Settings > Default apps on Sid's page, where the person makes the choice.
pub fn open_default_apps_settings() -> Result<()> {
    imp::open(SETTINGS_ADDRESS)
}

#[cfg(windows)]
mod imp {
    use windows::{
        Win32::{
            Foundation::ERROR_FILE_NOT_FOUND,
            System::Registry::{
                HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
                RRF_RT_REG_SZ, RegCreateKeyExW, RegGetValueW, RegSetValueExW,
            },
            UI::{
                Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW},
                WindowsAndMessaging::SW_SHOWNORMAL,
            },
        },
        core::{Owned, PCWSTR},
    };

    use super::{PROG_ID, RegistryValue};
    use crate::{Error, Result, native};

    pub(super) fn write(values: &[RegistryValue]) -> Result<()> {
        for value in values {
            set_value(value)?;
        }
        // SAFETY: an association change is announced with no item arguments.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
        Ok(())
    }

    fn set_value(value: &RegistryValue) -> Result<()> {
        let key_name = native::wide(&value.key);
        let mut opened = HKEY::default();
        // SAFETY: the key name is NUL-terminated and `opened` is a valid out-parameter.
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                native::pcwstr(&key_name),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut opened,
                None,
            )
        }
        .ok()
        .map_err(|error| native::os("RegCreateKeyExW", &error))?;
        // SAFETY: RegCreateKeyExW gave this call the handle, and nothing else closes it.
        let key = unsafe { Owned::new(opened) };
        let name = value.name.as_deref().map(native::wide);
        let name = name.as_deref().map_or(PCWSTR::null(), native::pcwstr);
        // REG_SZ data is UTF-16 including its terminating NUL, as bytes.
        let data: Vec<u8> = native::wide(&value.value)
            .iter()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        // SAFETY: `name` is null (the default value) or NUL-terminated, and `data` outlives the call.
        unsafe { RegSetValueExW(*key, name, None, REG_SZ, Some(&data)) }
            .ok()
            .map_err(|error| native::os("RegSetValueExW", &error))
    }

    pub(super) fn is_default() -> Result<bool> {
        for scheme in ["http", "https"] {
            let key = format!(
                r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\{scheme}\UserChoice"
            );
            match read_string(&key, "ProgId")? {
                Some(chosen) if chosen.eq_ignore_ascii_case(PROG_ID) => {}
                _ => return Ok(false),
            }
        }
        Ok(true)
    }

    /// A `REG_SZ` value below `HKEY_CURRENT_USER`; `None` when the key or the value is absent.
    fn read_string(key: &str, name: &str) -> Result<Option<String>> {
        let key = native::wide(key);
        let name = native::wide(name);
        let mut bytes = 0_u32;
        // SAFETY: both strings are NUL-terminated; only the size is asked for.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                native::pcwstr(&key),
                native::pcwstr(&name),
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut bytes),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        status
            .ok()
            .map_err(|error| native::os("RegGetValueW", &error))?;
        let mut buffer = vec![0_u16; (bytes as usize).div_ceil(2)];
        let mut capacity = (buffer.len() * 2) as u32;
        // SAFETY: `buffer` has `capacity` bytes, and the strings are NUL-terminated.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                native::pcwstr(&key),
                native::pcwstr(&name),
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut capacity),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        status
            .ok()
            .map_err(|error| native::os("RegGetValueW", &error))?;
        // The size counts the terminating NUL.
        let units = (capacity as usize / 2).saturating_sub(1).min(buffer.len());
        Ok(Some(String::from_utf16_lossy(&buffer[..units])))
    }

    pub(super) fn open(address: &str) -> Result<()> {
        let address = native::wide(address);
        let verb = native::wide("open");
        // SAFETY: both strings are NUL-terminated and outlive the call.
        let result = unsafe {
            ShellExecuteW(
                None,
                native::pcwstr(&verb),
                native::pcwstr(&address),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecuteW answers a number above 32 on success, and an error code up to 32 if not.
        let code = result.0 as isize;
        if code > 32 {
            Ok(())
        } else {
            Err(Error::Os {
                call: "ShellExecuteW",
                code: code as i32,
            })
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::RegistryValue;
    use crate::{Error, Result};

    pub(super) fn write(_values: &[RegistryValue]) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn is_default() -> Result<bool> {
        Err(Error::Unsupported)
    }

    pub(super) fn open(_address: &str) -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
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
}
