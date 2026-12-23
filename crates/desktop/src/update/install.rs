//! What the update does to this computer: finds the installed copy, checks an unpacked one,
//! unpacks an archive, and starts the helper that swaps the copies once Sid has quit.

use super::*;

/// What the helper does with the copy it replaces.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Swap {
    /// A newer copy goes in, and the one it replaces is kept beside it for going back.
    Install,
    /// The kept copy goes back in, and the one it replaces is deleted.
    GoBack,
    /// As `Install`, but Sid is not started again: an update fetched in the background, put in
    /// place because the person quit, as Chrome does.
    Quiet,
}

/// A helper is on its way to swap the copies, so nothing else may start one.
static SCHEDULED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a swap was already handed to a helper by this run of Sid.
pub(super) fn swap_scheduled() -> bool {
    SCHEDULED.load(std::sync::atomic::Ordering::SeqCst)
}

pub(super) fn swap_on_exit(
    installed: &Path,
    incoming: &Path,
    executable: &Path,
    swap: Swap,
) -> Result<(), String> {
    let folder = installed
        .parent()
        .ok_or("Sid could not find its install folder.")?;
    probe_writable(folder)?;
    let updates = updates_dir()?;
    fs::create_dir_all(&updates).map_err(|_| "Could not create the update folder.")?;
    let log = updates.join("update.log");
    let pid = std::process::id().to_string();

    let mut command = if cfg!(windows) {
        windows_helper(&updates, &pid, installed, incoming, executable, &log, swap)?
    } else {
        let script = updates.join("apply-update.sh");
        fs::write(&script, helper::posix()).map_err(|_| "Could not write the update helper.")?;
        let mut command = Command::new("/bin/sh");
        command
            .arg(&script)
            .arg(&pid)
            .arg(installed)
            .arg(incoming)
            .arg(executable)
            .arg(&log)
            .arg(match swap {
                Swap::Install | Swap::Quiet => "keep",
                Swap::GoBack => "drop",
            })
            .arg(if swap == Swap::Quiet {
                "quiet"
            } else {
                "start"
            });
        command
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    detach(&mut command);
    command
        .spawn()
        .map(|_child| SCHEDULED.store(true, std::sync::atomic::Ordering::SeqCst))
        .map_err(|_| "Could not start the update helper.".into())
}

/// The PowerShell process that swaps the copies on Windows. It works in the updates folder:
/// Windows cannot move a folder that is a process's working directory, and the one it would
/// inherit from Sid may be the install folder.
pub(super) fn windows_helper(
    updates: &Path,
    pid: &str,
    installed: &Path,
    incoming: &Path,
    executable: &Path,
    log: &Path,
    swap: Swap,
) -> Result<Command, String> {
    let script = updates.join("apply-update.ps1");
    fs::write(&script, helper::WINDOWS).map_err(|_| "Could not write the update helper.")?;
    let mut command = Command::new("powershell.exe");
    // An update leaves the copy it replaces beside the new one; going back does not.
    command
        .args(helper::windows_arguments(
            &script, pid, installed, incoming, executable, log, swap,
        ))
        .current_dir(updates);
    Ok(command)
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // Keep the helper alive when Sid's terminal or process group goes away.
    command.process_group(0);
}

#[cfg(windows)]
pub(super) fn detach(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    // No console window, and none of a terminal's Ctrl+C. Not DETACHED_PROCESS: given no console
    // at all, PowerShell ends without running its script.
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
}

#[cfg(not(any(unix, windows)))]
fn detach(_command: &mut Command) {}

/// Makes the person's own folder the one this process works in (`app::run` says why).
#[cfg(windows)]
pub(crate) fn leave_install_folder() {
    if let Some(home) = env::var_os("USERPROFILE") {
        let _ = env::set_current_dir(home);
    }
}

/// The installed copy this process runs from, and the executable's path inside that copy.
pub(super) fn installed_copy() -> Result<(PathBuf, PathBuf), String> {
    let executable = env::current_exe().map_err(|_| "Could not locate this Sid app.")?;
    let found: Option<PathBuf> = if cfg!(target_os = "macos") {
        executable
            .ancestors()
            .find(|path| path.extension().and_then(|ext| ext.to_str()) == Some("app"))
            .filter(|bundle| {
                bundle_string(bundle, "CFBundleIdentifier").as_deref() == Some(BUNDLE_ID)
            })
            .map(Path::to_path_buf)
    } else {
        executable
            .parent()
            .filter(|folder| folder.join(PACKAGE_MARKER).is_file())
            .map(Path::to_path_buf)
    };
    let installed = found.ok_or(
        "This copy of Sid was not installed from a release package, so it cannot update itself.",
    )?;
    let relative = executable
        .strip_prefix(&installed)
        .map_err(|_| "Sid could not find its executable in its install folder.")?
        .to_path_buf();
    Ok((installed, relative))
}

pub(super) fn bundle_string(bundle: &Path, key: &str) -> Option<String> {
    let info = plist::Value::from_file(bundle.join("Contents/Info.plist"))
        .ok()?
        .into_dictionary()?;
    info.get(key)?.as_string().map(str::to_owned)
}

/// Checks an unpacked copy before it may replace the installed one.
pub(super) fn verify_root(root: &Path, version: &Version, executable: &Path) -> Result<(), String> {
    if !root.join(executable).is_file() {
        return Err("The downloaded Sid update does not contain this app’s executable.".into());
    }
    let expected = version.to_string();
    if cfg!(target_os = "macos") {
        let identity_matches = bundle_string(root, "CFBundleIdentifier").as_deref()
            == Some(BUNDLE_ID)
            && bundle_string(root, "CFBundleShortVersionString").as_deref()
                == Some(expected.as_str());
        if !identity_matches {
            return Err("The downloaded Sid update is not the expected app.".into());
        }
        let signed = Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(root)
            .status()
            .is_ok_and(|status| status.success());
        if !signed {
            return Err("The downloaded Sid update failed its signature check.".into());
        }
    } else {
        let marker = fs::read_to_string(root.join(PACKAGE_MARKER)).unwrap_or_default();
        if marker.lines().next().map(str::trim) != Some(expected.as_str()) {
            return Err("The downloaded Sid update is not the expected version.".into());
        }
    }
    Ok(())
}

pub(crate) fn updates_dir() -> Result<PathBuf, String> {
    crate::app::data_dir()
        .map(|data| data.join("updates"))
        .map_err(|_| "Sid could not find its data folder.".into())
}

pub(super) fn probe_writable(folder: &Path) -> Result<(), String> {
    let probe = folder.join(".sid-update-probe");
    let created = fs::File::create(&probe).map(drop);
    created
        .and_then(|()| fs::remove_file(&probe))
        .map_err(|_| {
            "Sid cannot replace its own folder here. Download the release from the releases page instead."
                .into()
        })
}

pub(super) fn extract(archive: &Path, destination: &Path) -> Result<(), String> {
    let status = match env::consts::OS {
        "macos" => Command::new("/usr/bin/ditto")
            .arg("-x")
            .arg("-k")
            .arg(archive)
            .arg(destination)
            .status(),
        "windows" => {
            let mut tar = Command::new(windows_tar());
            tar.arg("-xf").arg(archive).arg("-C").arg(destination);
            // A console program started by one without a console opens a window of its own.
            #[cfg(windows)]
            detach(&mut tar);
            tar.status()
        }
        _ => Command::new("tar")
            .arg("-xzf")
            .arg(archive)
            .arg("-C")
            .arg(destination)
            .status(),
    };
    match status {
        Ok(status) if status.success() => Ok(()),
        _ => Err("The downloaded Sid update could not be unpacked.".into()),
    }
}

/// The system bsdtar reads zip archives. A GNU `tar` earlier on PATH, such as Git for Windows,
/// does not.
fn windows_tar() -> PathBuf {
    env::var_os("SystemRoot")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join("System32")
        .join("tar.exe")
}

pub(super) fn only_entry(folder: &Path) -> Result<PathBuf, String> {
    let mut entries = fs::read_dir(folder)
        .map_err(|_| "Could not read the unpacked update.")?
        .filter_map(Result::ok);
    let entry = entries
        .next()
        .ok_or("The downloaded Sid update is empty.")?;
    let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
    if entries.next().is_some() || !is_folder {
        return Err("The downloaded Sid update has an unexpected layout.".into());
    }
    Ok(entry.path())
}
