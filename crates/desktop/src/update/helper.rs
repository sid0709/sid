//! Scripts that swap the installed copy once Sid has quit. Each one restores the copy that was
//! installed and starts it again when the swap fails, so a failed update never leaves the user
//! without Sid.

use std::{
    ffi::{OsStr, OsString},
    path::Path,
};

use super::Swap;

/// The swap, for a POSIX shell. Arguments: Sid process id, installed copy, the copy to put in its
/// place (a verified update, or the kept earlier copy), executable inside the copy, log file, and
/// `keep` to leave the replaced copy beside the new one as `<installed>.previous` (an update) or
/// anything else to delete it (going back), and `quiet` to leave Sid not started afterwards (an
/// update made because the person quit) or anything else to start it.
pub(super) const POSIX_SWAP: &str = r#"#!/bin/sh
exec >>"$5" 2>&1
echo "$(date) waiting for Sid $1 to quit"
while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
installed="$2"
incoming="$3"
previous="$installed.previous"
aside="$installed.replaced"
rm -rf "$aside"
if mv "$installed" "$aside" && mv "$incoming" "$installed"; then
  if [ "$6" = keep ]; then
    rm -rf "$previous"
    mv "$aside" "$previous" || rm -rf "$aside"
    echo "$(date) installed the new copy and kept the earlier one"
  else
    rm -rf "$aside"
    echo "$(date) went back to the earlier copy"
  fi
else
  echo "$(date) the swap failed; keeping the copy that was installed"
  [ -e "$installed" ] || mv "$aside" "$installed"
fi
"#;

/// Starting Sid again, after the swap. Kept apart so the tests run the swap and never open an app.
pub(super) const POSIX_START: &str = r#"[ "$7" = quiet ] && exit 0
if [ "$(uname -s)" = "Darwin" ]; then
  open "$installed"
else
  "$installed/$4" >/dev/null 2>&1 &
fi
"#;

/// The whole script for a POSIX shell.
pub(super) fn posix() -> String {
    format!("{POSIX_SWAP}{POSIX_START}")
}

/// The swap on Windows, for PowerShell: the same steps as the shell script above. Its parameters
/// are Sid's process id, the installed copy, the copy to put in its place, the executable inside
/// it and the log file, and `-Keep` to leave the replaced copy beside the new one as
/// `<installed>.previous` (an update) or to delete it (going back). The copy that was installed
/// is put back when the swap fails, and Sid is started again whatever happened, unless `-NoStart`
/// says it is not to be.
///
/// `$ErrorActionPreference = 'Stop'` is what makes the `try` blocks see a failure: without it a
/// `Move-Item` that cannot finish (a file in the folder still open) only writes an error, the
/// script goes on as if it had worked, and the next `Move-Item` puts the new copy inside the old
/// folder.
pub(super) const WINDOWS: &str = r#"param(
    [int]$ProcessId,
    [string]$Installed,
    [string]$Staged,
    [string]$Executable,
    [string]$Log,
    [switch]$Keep,
    [switch]$NoStart
)
$ErrorActionPreference = 'Stop'
try { Start-Transcript -Path $Log -Append | Out-Null } catch { }
$process = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
if ($process) { $process.WaitForExit() }
$previous = "${Installed}.previous"
$aside = "${Installed}.replaced"
$swapped = $false
try {
    if (Test-Path -LiteralPath $aside) { Remove-Item -LiteralPath $aside -Recurse -Force }
    # Sid's helper processes can still be closing files in the folder for a moment after Sid quits.
    for ($attempt = 1; ; $attempt++) {
        try { Move-Item -LiteralPath $Installed -Destination $aside; break }
        catch { if ($attempt -ge 20) { throw }; Start-Sleep -Milliseconds 500 }
    }
    try {
        Move-Item -LiteralPath $Staged -Destination $Installed
        $swapped = $true
    } catch {
        Write-Output "The swap failed; putting back the copy that was installed: $_"
        if (Test-Path -LiteralPath $Installed) { Remove-Item -LiteralPath $Installed -Recurse -Force }
        Move-Item -LiteralPath $aside -Destination $Installed
    }
    if ($swapped -and $Keep) {
        if (Test-Path -LiteralPath $previous) { Remove-Item -LiteralPath $previous -Recurse -Force }
        Move-Item -LiteralPath $aside -Destination $previous
        Write-Output "Installed the new copy and kept the earlier one."
    } elseif ($swapped) {
        Remove-Item -LiteralPath $aside -Recurse -Force
        Write-Output "Went back to the earlier copy."
    }
} catch {
    Write-Output "The update did not finish: $_"
}
if (-not $NoStart) { Start-Process -FilePath (Join-Path -Path $Installed -ChildPath $Executable) }
try { Stop-Transcript | Out-Null } catch { }
"#;

/// What `powershell.exe` is started with to run `script`: the options that keep it quiet and
/// unrestricted, then the script's parameters in the order it declares them, and `-Keep` when
/// the copy it replaces is to be kept beside the new one, and `-NoStart` when Sid is not to be
/// started again.
pub(super) fn windows_arguments(
    script: &Path,
    process: &str,
    installed: &Path,
    incoming: &Path,
    executable: &Path,
    log: &Path,
    swap: Swap,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = [
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-File",
    ]
    .map(OsString::from)
    .into();
    arguments.push(script.into());
    for (name, value) in [
        ("-ProcessId", OsStr::new(process)),
        ("-Installed", installed.as_os_str()),
        ("-Staged", incoming.as_os_str()),
        ("-Executable", executable.as_os_str()),
        ("-Log", log.as_os_str()),
    ] {
        arguments.push(name.into());
        arguments.push(value.into());
    }
    if swap != Swap::GoBack {
        arguments.push("-Keep".into());
    }
    if swap == Swap::Quiet {
        arguments.push("-NoStart".into());
    }
    arguments
}

/// The swap is run for real, in a temporary folder, with the process id of a process that has
/// already exited, so it does not wait.
#[cfg(all(test, unix))]
mod tests {
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
    };

    use super::*;

    /// A folder standing for an install, holding a file that says which copy it is.
    fn copy(folder: &Path, name: &str, which: &str) -> PathBuf {
        let path = folder.join(name);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("which"), which).unwrap();
        path
    }

    fn which(path: &Path) -> Option<String> {
        fs::read_to_string(path.join("which")).ok()
    }

    /// Runs the swap and returns its log.
    fn swap(folder: &Path, installed: &Path, incoming: &Path, mode: &str) -> String {
        let script = folder.join("swap.sh");
        fs::write(&script, POSIX_SWAP).unwrap();
        let mut gone = Command::new("/bin/sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        let pid = gone.id();
        gone.wait().unwrap();
        let log = folder.join("update.log");
        let status = Command::new("/bin/sh")
            .arg(&script)
            .arg(pid.to_string())
            .arg(installed)
            .arg(incoming)
            .arg("bin/sid")
            .arg(&log)
            .arg(mode)
            .status()
            .unwrap();
        assert!(status.success());
        fs::read_to_string(log).unwrap()
    }

    #[test]
    fn an_update_goes_in_and_the_copy_it_replaced_is_kept_beside_it() {
        let folder = tempfile::tempdir().unwrap();
        let installed = copy(folder.path(), "SID.app", "0.1.0");
        let staged = copy(folder.path(), "staged", "0.2.0");
        let log = swap(folder.path(), &installed, &staged, "keep");
        assert!(log.contains("kept the earlier one"), "{log}");
        assert_eq!(which(&installed).as_deref(), Some("0.2.0"));
        assert_eq!(
            which(&folder.path().join("SID.app.previous")).as_deref(),
            Some("0.1.0")
        );
        assert!(!staged.exists());
        assert!(!folder.path().join("SID.app.replaced").exists());
    }

    #[test]
    fn the_next_update_replaces_the_copy_that_was_kept() {
        let folder = tempfile::tempdir().unwrap();
        let installed = copy(folder.path(), "SID.app", "0.2.0");
        let kept = copy(folder.path(), "SID.app.previous", "0.1.0");
        let staged = copy(folder.path(), "staged", "0.3.0");
        swap(folder.path(), &installed, &staged, "keep");
        assert_eq!(which(&installed).as_deref(), Some("0.3.0"));
        assert_eq!(which(&kept).as_deref(), Some("0.2.0"));
    }

    #[test]
    fn going_back_puts_the_kept_copy_in_place_and_deletes_the_one_it_replaces() {
        let folder = tempfile::tempdir().unwrap();
        let installed = copy(folder.path(), "SID.app", "0.2.0");
        let kept = copy(folder.path(), "SID.app.previous", "0.1.0");
        let log = swap(folder.path(), &installed, &kept, "drop");
        assert!(log.contains("went back"), "{log}");
        assert_eq!(which(&installed).as_deref(), Some("0.1.0"));
        assert!(!kept.exists(), "the kept copy was used up");
        assert!(!folder.path().join("SID.app.replaced").exists());
        // Nothing is left to go back to until the next update.
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 3);
    }

    #[test]
    fn a_swap_that_cannot_finish_leaves_the_installed_copy_as_it_was() {
        let folder = tempfile::tempdir().unwrap();
        let installed = copy(folder.path(), "SID.app", "0.1.0");
        let kept = copy(folder.path(), "SID.app.previous", "0.0.9");
        let log = swap(
            folder.path(),
            &installed,
            &folder.path().join("missing"),
            "keep",
        );
        assert!(log.contains("the swap failed"), "{log}");
        assert_eq!(which(&installed).as_deref(), Some("0.1.0"));
        assert_eq!(
            which(&kept).as_deref(),
            Some("0.0.9"),
            "the kept copy stays"
        );
        assert!(!folder.path().join("SID.app.replaced").exists());
    }

    #[test]
    fn a_folder_with_spaces_in_its_name_is_swapped_like_any_other() {
        let folder = tempfile::tempdir().unwrap();
        let installed = copy(folder.path(), "My Apps/SID Browser.app", "0.1.0");
        let staged = copy(folder.path(), "stage here/app", "0.2.0");
        swap(folder.path(), &installed, &staged, "keep");
        assert_eq!(which(&installed).as_deref(), Some("0.2.0"));
        assert_eq!(
            which(&folder.path().join("My Apps/SID Browser.app.previous")).as_deref(),
            Some("0.1.0")
        );
    }

    /// Runs the part of the script that starts Sid again, with `open` replaced by a program that
    /// only leaves a mark, and says whether Sid was started.
    #[cfg(target_os = "macos")]
    fn started(folder: &Path, mode: &str) -> bool {
        let tools = folder.join("tools");
        fs::create_dir_all(&tools).unwrap();
        let mark = folder.join("started");
        let open = tools.join("open");
        fs::write(&open, format!("#!/bin/sh\ntouch '{}'\n", mark.display())).unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&open, fs::Permissions::from_mode(0o755)).unwrap();
        let script = folder.join("start.sh");
        fs::write(&script, format!("installed=/x\n{POSIX_START}")).unwrap();
        let path = format!("{}:/usr/bin:/bin", tools.display());
        let status = Command::new("/bin/sh")
            .env("PATH", path)
            .args([
                script.to_str().unwrap(),
                "1",
                "2",
                "3",
                "bin/sid",
                "5",
                "keep",
                mode,
            ])
            .status()
            .unwrap();
        assert!(status.success());
        mark.exists()
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_update_made_on_quitting_does_not_start_sid_again_and_the_others_do() {
        let folder = tempfile::tempdir().unwrap();
        assert!(!started(folder.path(), "quiet"));
        assert!(started(folder.path(), "start"));
    }

    #[test]
    fn the_tests_never_start_an_app() {
        assert!(!POSIX_SWAP.contains("open "));
        assert!(!POSIX_SWAP.contains("&\n"));
        let whole = posix();
        assert!(whole.starts_with(POSIX_SWAP) && whole.ends_with(POSIX_START));
        assert!(whole.contains(r#"open "$installed""#));
    }
}

/// What is checked on every system is the script's text: that it is the shell script's swap, with
/// the same care about what is deleted and when. On Windows it is also run (`windows_swap_tests`).
#[cfg(test)]
mod windows_tests {
    use super::*;

    /// Where `text` first is in the script.
    fn at(text: &str) -> usize {
        WINDOWS
            .find(text)
            .unwrap_or_else(|| panic!("the script has no {text:?}"))
    }

    #[test]
    fn a_failing_command_stops_the_script_so_that_the_catch_blocks_see_it() {
        assert!(at("$ErrorActionPreference = 'Stop'") < at("Move-Item"));
        assert!(at("$ErrorActionPreference = 'Stop'") < at("Remove-Item"));
        // Logging never decides whether an update goes in.
        assert!(
            WINDOWS.contains("try { Start-Transcript -Path $Log -Append | Out-Null } catch { }")
        );
        assert!(WINDOWS.contains("try { Stop-Transcript | Out-Null } catch { }"));
    }

    #[test]
    fn the_installed_copy_goes_aside_and_the_new_one_in_before_anything_is_deleted() {
        let aside = at(r#"$aside = "${Installed}.replaced""#);
        let first_move = at("Move-Item -LiteralPath $Installed -Destination $aside");
        let second_move = at("Move-Item -LiteralPath $Staged -Destination $Installed");
        let keep = at("if ($swapped -and $Keep)");
        let back = at("elseif ($swapped)");
        assert!(aside < first_move && first_move < second_move);
        // What the earlier copies are deleted after: the move of the new copy into place worked.
        assert!(second_move < at("$swapped = $true"));
        assert!(at("$swapped = $true") < keep && keep < back);
        for deleted in [
            "Remove-Item -LiteralPath $previous",
            "Remove-Item -LiteralPath $aside -Recurse -Force\n        Write-Output \"Went back",
        ] {
            assert!(
                at(deleted) > keep,
                "{deleted:?} is deleted before the swap worked"
            );
        }
        // The copy that is put in place is only ever moved, never deleted.
        assert_eq!(WINDOWS.matches("$Staged").count(), 2, "declared and moved");
        assert!(!WINDOWS.contains("Remove-Item -LiteralPath $Staged"));
    }

    #[test]
    fn an_update_keeps_the_earlier_copy_and_going_back_deletes_the_newer_one() {
        assert!(WINDOWS.contains("[switch]$Keep"));
        let keep = at("if ($swapped -and $Keep)");
        let back = at("elseif ($swapped)");
        // The kept copy takes the place of the one kept before it, which goes first.
        assert!(at("Remove-Item -LiteralPath $previous") > keep);
        assert!(
            at("Move-Item -LiteralPath $aside -Destination $previous")
                > at("Remove-Item -LiteralPath $previous")
        );
        assert!(at("Move-Item -LiteralPath $aside -Destination $previous") < back);
        // Going back leaves no `.previous` of its own to keep: the newer copy is deleted.
        assert!(WINDOWS[back..].contains("Remove-Item -LiteralPath $aside -Recurse -Force"));
        assert!(!WINDOWS[back..].contains("-Destination $previous"));
    }

    #[test]
    fn a_swap_that_fails_puts_the_installed_copy_back_and_sid_starts_anyway() {
        let failed = at("The swap failed; putting back the copy that was installed");
        assert!(failed > at("Move-Item -LiteralPath $Staged -Destination $Installed"));
        // What the failed move left in the install folder goes, then the copy that was put
        // aside takes its place again.
        let cleared = at("Remove-Item -LiteralPath $Installed");
        let restore = at("Move-Item -LiteralPath $aside -Destination $Installed");
        assert!(failed < cleared && cleared < restore);
        assert!(restore < at("$swapped -and $Keep"));
        // After every try and catch, whatever they did.
        assert!(at("Start-Process") > at(r#"Write-Output "The update did not finish: $_""#));
        assert_eq!(WINDOWS.matches("Start-Process").count(), 1);
    }

    #[test]
    fn the_script_is_balanced() {
        for (open, close) in [('{', '}'), ('(', ')')] {
            assert_eq!(
                WINDOWS.matches(open).count(),
                WINDOWS.matches(close).count(),
                "{open} and {close} do not pair up"
            );
        }
        assert_eq!(
            WINDOWS.matches('"').count() % 2,
            0,
            "a string is not closed"
        );
    }

    #[test]
    fn the_arguments_are_the_scripts_parameters_and_keep_only_for_an_update() {
        let with = |swap| -> Vec<String> {
            windows_arguments(
                Path::new(r"C:\Sid\updates\apply-update.ps1"),
                "42",
                Path::new(r"C:\Program Files\Sid"),
                Path::new(r"C:\Sid\updates\0.2.0\app"),
                Path::new("SID.exe"),
                Path::new(r"C:\Sid\updates\update.log"),
                swap,
            )
            .iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect()
        };
        let arguments = |keep| with(if keep { Swap::Install } else { Swap::GoBack });
        let update = arguments(true);
        assert_eq!(
            update,
            [
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
                r"C:\Sid\updates\apply-update.ps1",
                "-ProcessId",
                "42",
                "-Installed",
                r"C:\Program Files\Sid",
                "-Staged",
                r"C:\Sid\updates\0.2.0\app",
                "-Executable",
                "SID.exe",
                "-Log",
                r"C:\Sid\updates\update.log",
                "-Keep",
            ]
        );
        let back = arguments(false);
        assert_eq!(back, update[..update.len() - 1], "going back has no -Keep");
        let quiet = with(Swap::Quiet);
        assert_eq!(
            quiet[..quiet.len() - 1],
            update[..],
            "an update made on quitting adds"
        );
        assert_eq!(quiet.last().map(String::as_str), Some("-NoStart"));
        // Each name it passes is a parameter the script declares.
        for name in update.iter().filter(|argument| {
            argument.starts_with('-')
                && !["-NoProfile", "-ExecutionPolicy", "-WindowStyle", "-File"]
                    .contains(&argument.as_str())
        }) {
            assert!(WINDOWS.contains(&format!("${}", &name[1..])), "{name}");
        }
    }
}
