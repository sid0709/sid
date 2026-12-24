//! The Windows side of setup: where things go, the Start menu shortcut, Sid among the browsers Windows offers, its
//! line in Settings > Apps, and starting the app. The registry entries of the browser are the app's own
//! (`platform_windows::default_browser`); everything is below `HKEY_CURRENT_USER`.

use std::fmt::Display;
use std::io::ErrorKind;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use platform_windows::{APP_USER_MODEL_ID, default_browser, shortcut};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteTreeW,
    RegSetValueExW,
};
use windows::core::PCWSTR;

use crate::files::{self, Places};

/// The line of Sid in Settings > Apps.
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Sid";
/// No console window for a program started here.
const NO_WINDOW: u32 = 0x0800_0000;

fn said<E: Display>(what: &str) -> impl Fn(E) -> String + '_ {
    move |error| format!("Setup could not {what}: {error}")
}

fn folder(variable: &str) -> Result<PathBuf, String> {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .ok_or_else(|| format!("Setup cannot find the {variable} folder of your account."))
}

pub(crate) fn places() -> Result<Places, String> {
    Ok(Places {
        programs: folder("LOCALAPPDATA")?.join("Programs"),
    })
}

fn start_menu_link() -> Result<PathBuf, String> {
    Ok(folder("APPDATA")?.join(r"Microsoft\Windows\Start Menu\Programs\Sid.lnk"))
}

/// The person's desktop, which OneDrive may have moved.
fn desktop_link() -> Result<PathBuf, String> {
    // SAFETY: a known folder id; the path it gives back is freed once copied.
    let desktop = unsafe {
        let found = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)
            .map_err(said("find your desktop"))?;
        let path = found.to_string();
        CoTaskMemFree(Some(found.0.cast()));
        path.map_err(said("find your desktop"))?
    };
    Ok(PathBuf::from(desktop).join("Sid.lnk"))
}

pub(crate) fn has_desktop_shortcut() -> bool {
    desktop_link().is_ok_and(|link| link.is_file())
}

/// Puts Sid's shortcut on the desktop, or takes it away, as `on` says.
pub(crate) fn set_desktop_shortcut(places: &Places, on: bool) -> Result<(), String> {
    let link = desktop_link()?;
    if !on {
        return removed_file(&link, "remove the desktop shortcut");
    }
    shortcut::create(
        &link,
        &places.app().join("SID.exe"),
        "",
        "Sid browser",
        None,
        Some(APP_USER_MODEL_ID),
    )
    .map_err(said("add a desktop shortcut"))
}

fn removed_file(path: &std::path::Path, what: &str) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(said(what)(error)),
        _ => Ok(()),
    }
}

/// Windows lets only the person choose the default browser: open Settings at Sid's line.
pub(crate) fn choose_default_browser() -> Result<(), String> {
    let address = wide(&format!(
        "ms-settings:defaultapps?registeredAppUser={}",
        default_browser::REGISTERED_NAME
    ));
    let open = wide("open");
    // SAFETY: NUL-terminated strings that outlive the call.
    let shown = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(open.as_ptr()),
            PCWSTR(address.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // A value of 32 or less is an error code.
    if shown.0 as usize > 32 {
        Ok(())
    } else {
        Err("Setup could not open Windows Settings.".into())
    }
}

/// Where Sid keeps its profiles, history and passwords (`app::data_dir` of the app).
pub(crate) fn data_folder() -> Result<PathBuf, String> {
    Ok(folder("LOCALAPPDATA")?.join("SID"))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn done(result: WIN32_ERROR, what: &str) -> Result<(), String> {
    result.ok().map_err(said(what))
}

/// A key below `HKEY_CURRENT_USER`, open for writing.
struct Key(HKEY);

impl Key {
    fn create(path: &str) -> Result<Self, String> {
        let path = wide(path);
        let mut opened = HKEY::default();
        // SAFETY: the path is NUL-terminated and `opened` is a valid out-parameter.
        let result = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut opened,
                None,
            )
        };
        done(result, "write to the registry")?;
        Ok(Self(opened))
    }

    fn set(&self, name: &str, kind: REG_VALUE_TYPE, data: &[u8]) -> Result<(), String> {
        let name = wide(name);
        // SAFETY: the key is open, the name is NUL-terminated and `data` outlives the call.
        let result =
            unsafe { RegSetValueExW(self.0, PCWSTR(name.as_ptr()), None, kind, Some(data)) };
        done(result, "write to the registry")
    }

    fn text(&self, name: &str, value: &str) -> Result<(), String> {
        let data: Vec<u8> = wide(value)
            .iter()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        self.set(name, REG_SZ, &data)
    }

    fn number(&self, name: &str, value: u32) -> Result<(), String> {
        self.set(name, REG_DWORD, &value.to_le_bytes())
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: this is the only owner of the handle. A close that fails leaves nothing to do.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Removing what is not there is fine.
fn removed(result: WIN32_ERROR) -> Result<(), String> {
    if result == ERROR_SUCCESS || result == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        done(result, "remove Sid's registry entries")
    }
}

/// The keys that are Sid's alone, removed with all they hold, and the values Sid added to keys it shares.
fn removals() -> (Vec<String>, Vec<(String, &'static str)>) {
    let trees = vec![
        format!(r"Software\Classes\{}", default_browser::PROG_ID),
        default_browser::CLIENT_KEY.to_owned(),
        UNINSTALL_KEY.to_owned(),
    ];
    let mut values = vec![(
        r"Software\RegisteredApplications".to_owned(),
        default_browser::REGISTERED_NAME,
    )];
    values.extend(default_browser::HTML_EXTENSIONS.iter().map(|extension| {
        (
            format!(r"Software\Classes\{extension}\OpenWithProgids"),
            default_browser::PROG_ID,
        )
    }));
    (trees, values)
}

pub(crate) fn register(places: &Places, version: &str) -> Result<(), String> {
    let app = places.app();
    let exe = app.join("SID.exe");
    shortcut::create(
        &start_menu_link()?,
        &exe,
        "",
        "Sid browser",
        None,
        Some(APP_USER_MODEL_ID),
    )
    .map_err(said("add Sid to the Start menu"))?;
    default_browser::register(&exe).map_err(said("add Sid to the browsers Windows offers"))?;

    let uninstall = format!(
        "\"{}\" --uninstall",
        places.setup().join("uninstall.exe").display()
    );
    let key = Key::create(UNINSTALL_KEY)?;
    key.text("DisplayName", "Sid")?;
    key.text("DisplayVersion", version)?;
    key.text("Publisher", "Sid")?;
    key.text("DisplayIcon", &format!("{},0", exe.display()))?;
    key.text("InstallLocation", &app.display().to_string())?;
    key.text("UninstallString", &uninstall)?;
    key.text("QuietUninstallString", &format!("{uninstall} --quiet"))?;
    key.number("EstimatedSize", files::size_kb(&app))?;
    key.number("NoModify", 1)?;
    key.number("NoRepair", 1)
}

pub(crate) fn unregister(_places: &Places) -> Result<(), String> {
    removed_file(&start_menu_link()?, "remove the Start menu entry")?;
    removed_file(&desktop_link()?, "remove the desktop shortcut")?;
    let (trees, values) = removals();
    for tree in trees {
        let tree = wide(&tree);
        // SAFETY: the name is NUL-terminated.
        removed(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(tree.as_ptr())) })?;
    }
    for (key, name) in values {
        let (key, name) = (wide(&key), wide(name));
        // SAFETY: both names are NUL-terminated.
        removed(unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
            )
        })?;
    }
    Ok(())
}

pub(crate) fn launch(places: &Places) -> Result<(), String> {
    // Never from inside the app's folder, which updates replace.
    let home = folder("USERPROFILE")?;
    Command::new(places.app().join("SID.exe"))
        .current_dir(home)
        .spawn()
        .map(drop)
        .map_err(said("start Sid"))
}

/// The uninstaller cannot delete the folder it runs from: a shell does, a moment after this program ends.
pub(crate) fn remove_setup_later(places: &Places) -> Result<(), String> {
    let folder = places.setup();
    Command::new(std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into()))
        .raw_arg(format!(
            "/d /s /c \"ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"\"",
            folder.display()
        ))
        .creation_flags(NO_WINDOW)
        .current_dir(std::env::temp_dir())
        .spawn()
        .map(drop)
        .map_err(said("remove its last files"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything the app writes to be offered as a browser goes again on uninstall.
    #[test]
    fn every_registry_entry_of_the_browser_is_removed() {
        let (trees, values) = removals();
        for written in default_browser::registry_values(r"C:\Sid\SID.exe") {
            let in_a_tree = trees
                .iter()
                .any(|tree| written.key == *tree || written.key.starts_with(&format!(r"{tree}\")));
            let as_a_value = values
                .iter()
                .any(|(key, name)| written.key == *key && written.name.as_deref() == Some(*name));
            assert!(
                in_a_tree || as_a_value,
                "left behind: {} {:?}",
                written.key,
                written.name
            );
        }
    }
}
