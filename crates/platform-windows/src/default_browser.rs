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

/// Writes one value below `HKEY_CURRENT_USER`.
#[cfg(windows)]
pub(crate) fn set_value(value: &RegistryValue) -> Result<()> {
    imp::set_value(value)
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

    pub(super) fn set_value(value: &RegistryValue) -> Result<()> {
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
mod tests;
