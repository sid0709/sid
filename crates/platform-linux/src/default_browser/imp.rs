//! The registration on systems with the XDG tools: files in the data folder, then the tools.

use std::{
    env,
    ffi::{OsStr, OsString},
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use super::{IconFile, MIME_TYPES, desktop_entry, names_sid};
use crate::{DESKTOP_ID, Error, Result, sandbox};

pub(super) fn register(exe: &Path, icons: &[IconFile<'_>]) -> Result<()> {
    if sandbox::is_flatpak() {
        return Err(Error::Sandboxed(
            "Sid runs in a sandbox, so it cannot set the default browser itself: choose Sid in your desktop's Default Applications settings.".into(),
        ));
    }
    let data = data_home()?;
    let target = launch_path(exe, env::var_os("APPIMAGE"));
    write_files(&data, &target, icons)?;
    // The caches only make the new entry visible sooner; a desktop without these tools
    // finds it by itself.
    best_effort(
        "update-desktop-database",
        [data.join("applications").as_os_str()],
    );
    if !icons.is_empty() {
        best_effort(
            "gtk-update-icon-cache",
            [
                OsStr::new("-f"),
                OsStr::new("-t"),
                data.join("icons/hicolor").as_os_str(),
            ],
        );
    }
    let set = run("xdg-settings", ["set", "default-web-browser", DESKTOP_ID])?;
    if !set.status.success() {
        return Err(Error::Io(
            "Your desktop rejected the default browser change.".into(),
        ));
    }
    // `xdg-settings` already does this on most desktops; asking again is harmless.
    let mut arguments = vec!["default", DESKTOP_ID];
    arguments.extend(MIME_TYPES);
    best_effort("xdg-mime", &arguments);
    Ok(())
}

pub(super) fn is_default() -> Result<bool> {
    match run("xdg-settings", ["get", "default-web-browser"]) {
        Ok(output) if output.status.success() => {
            return Ok(names_sid(&String::from_utf8_lossy(&output.stdout)));
        }
        Ok(_) | Err(Error::Unavailable(_)) => {}
        Err(error) => return Err(error),
    }
    let output = run("xdg-mime", ["query", "default", "x-scheme-handler/https"])?;
    Ok(output.status.success() && names_sid(&String::from_utf8_lossy(&output.stdout)))
}

/// What the desktop file should start: the AppImage file itself when Sid runs from one (the
/// running program is then inside a mount that is gone after Sid quits), else `exe`.
pub(super) fn launch_path(exe: &Path, appimage: Option<OsString>) -> PathBuf {
    appimage
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())
        .unwrap_or_else(|| exe.to_path_buf())
}

/// The folder of the person's own data: `$XDG_DATA_HOME`, or `~/.local/share`.
fn data_home() -> Result<PathBuf> {
    let absolute = |path: OsString| {
        let path = PathBuf::from(path);
        path.is_absolute().then_some(path)
    };
    env::var_os("XDG_DATA_HOME")
        .and_then(absolute)
        .or_else(|| {
            env::var_os("HOME")
                .and_then(absolute)
                .map(|home| home.join(".local/share"))
        })
        .ok_or_else(|| Error::Unavailable("There is no data folder for this person.".into()))
}

/// Writes the desktop file and the icons under `data`, each through a temporary file that is
/// renamed into place, so that no program reads half a file.
pub(super) fn write_files(data: &Path, exe: &Path, icons: &[IconFile<'_>]) -> Result<()> {
    if !exe.is_absolute() {
        return Err(Error::Invalid("Sid's path is not absolute.".into()));
    }
    let path = exe
        .to_str()
        .filter(|path| !path.chars().any(char::is_control))
        .ok_or_else(|| {
            Error::Invalid("Sid's installation path cannot be registered.".into())
        })?;
    for icon in icons {
        let folder = data.join(format!("icons/hicolor/{0}x{0}/apps", icon.size));
        write_atomically(&folder, &format!("{}.png", crate::APP_ID), icon.png)?;
    }
    let entry = desktop_entry(Path::new(path), crate::APP_ID);
    write_atomically(&data.join("applications"), DESKTOP_ID, entry.as_bytes())?;
    Ok(())
}

fn write_atomically(folder: &Path, name: &str, content: &[u8]) -> Result<()> {
    fs::create_dir_all(folder)?;
    let temporary = folder.join(format!(".{name}.{}.tmp", std::process::id()));
    let result =
        fs::write(&temporary, content).and_then(|()| fs::rename(&temporary, folder.join(name)));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    Ok(result?)
}

/// Runs `program` with `arguments` and waits. A program that is not installed is
/// `Unavailable`, naming it.
fn run<I, S>(program: &str, arguments: I) -> Result<Output>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => Error::Unavailable(format!(
                "{program} is not installed, so Sid cannot ask your desktop about the default browser."
            )),
            _ => Error::Io(error.to_string()),
        })
}

fn best_effort<I, S>(program: &str, arguments: I)
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let _ = run(program, arguments);
}

#[cfg(test)]
pub(super) mod tests;
