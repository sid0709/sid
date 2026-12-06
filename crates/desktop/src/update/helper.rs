//! Scripts that swap the installed copy once Sid has quit. Each one restores the copy that was
//! installed and starts it again when the swap fails, so a failed update never leaves the user
//! without Sid.

/// The swap, for a POSIX shell. Arguments: Sid process id, installed copy, the copy to put in its
/// place (a verified update, or the kept earlier copy), executable inside the copy, log file, and
/// `keep` to leave the replaced copy beside the new one as `<installed>.previous` (an update) or
/// anything else to delete it (going back).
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
pub(super) const POSIX_START: &str = r#"if [ "$(uname -s)" = "Darwin" ]; then
  open "$installed"
else
  "$installed/$4" >/dev/null 2>&1 &
fi
"#;

/// The whole script for a POSIX shell.
pub(super) fn posix() -> String {
    format!("{POSIX_SWAP}{POSIX_START}")
}

/// The swap on Windows. It deletes the replaced copy once the new one is in place, so no earlier
/// copy is kept there and Settings > About offers no way back.
pub(super) const WINDOWS: &str = r#"param(
    [int]$ProcessId,
    [string]$Installed,
    [string]$Staged,
    [string]$Executable,
    [string]$Log
)
Start-Transcript -Path $Log -Append | Out-Null
$process = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
if ($process) { $process.WaitForExit() }
$previous = "${Installed}.previous"
try {
    if (Test-Path -LiteralPath $previous) { Remove-Item -LiteralPath $previous -Recurse -Force }
    Move-Item -LiteralPath $Installed -Destination $previous
    try {
        Move-Item -LiteralPath $Staged -Destination $Installed
        Remove-Item -LiteralPath $previous -Recurse -Force -ErrorAction SilentlyContinue
        Write-Output "Installed the update."
    } catch {
        Write-Output "Restoring the previous copy: $_"
        if (-not (Test-Path -LiteralPath $Installed)) { Move-Item -LiteralPath $previous -Destination $Installed }
    }
} catch {
    Write-Output "The update failed: $_"
}
Start-Process -FilePath (Join-Path -Path $Installed -ChildPath $Executable)
Stop-Transcript | Out-Null
"#;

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

    #[test]
    fn the_tests_never_start_an_app() {
        assert!(!POSIX_SWAP.contains("open "));
        assert!(!POSIX_SWAP.contains("&\n"));
        let whole = posix();
        assert!(whole.starts_with(POSIX_SWAP) && whole.ends_with(POSIX_START));
        assert!(whole.contains(r#"open "$installed""#));
    }
}
